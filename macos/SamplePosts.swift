// Bài mẫu kiểu page tin IT/AI Việt Nam, chép từ ảnh chụp người dùng gửi.
// Chỉ dùng để Claude học văn phong (nhịp câu, cách mở, cách liệt kê), không chép nội dung.
let samplePostsIT = """
‼️ 25 năm kinh nghiệm trong ngành IT vẫn bị sa thải, nam kỹ sư Big Tech tiết lộ cái giá của việc dành cả thanh xuân cho công việc! 💀

Một kỹ sư phần mềm ngoài 40 tuổi, chủ kênh Asian Dad Energy, đã thu hút hơn 1,4 triệu lượt xem khi chia sẻ câu chuyện mất việc sau 25 năm làm việc trong ngành công nghệ.

Từng có mức thu nhập cao, làm việc tại một tập đoàn công nghệ lớn, trải qua nhiều lần thăng tiến và dành hàng chục năm xây dựng sự nghiệp. Đổi lại là những giờ làm việc kéo dài, áp lực liên tục và không ít khoảnh khắc đáng quý bên gia đình bị bỏ lỡ.

Câu chuyện này cũng là lời nhắc nhở dành cho những ai đang học và làm việc trong ngành IT:
→ 25 năm kinh nghiệm không đảm bảo bạn sẽ có một công việc ổn định.
→ Lương cao không đồng nghĩa với an toàn tài chính.
→ Công nghệ, AI và xu hướng thuê nhân sự ở nước ngoài đang thay đổi thị trường lao động.

Nếu ngày mai công ty thông báo sa thải, ngoài kinh nghiệm và một bản CV, bạn còn có gì để bắt đầu lại?

---

[Job 25 USD/giờ] Cảnh sát chính tả bắt lỗi AI

Anh em hay bắt lỗi chính tả trong group đâu rồi, có cơ hội dùng năng lực đúng chỗ rồi nè.

Job này là đọc, đánh giá và sửa nội dung chatbot bằng tiếng Việt lẫn tiếng Anh.
• Bảo viết ngắn mà AI viết nguyên bài văn tế, bắt lỗi.
• Yêu cầu giọng thân thiện mà nó viết như công văn đòi nợ, chỉnh.
• Trả lời sai nhưng tự tin như vừa bảo vệ luận án xong, cũng phải phát hiện ra.

Nói vui là làm giám khảo cho AI, nhưng muốn chấm được thì mình cũng phải chắc kiến thức, giỏi ngôn ngữ và đọc kỹ.

Thù lao khởi điểm từ 25 USD/giờ, làm tại nhà, tự chọn thời gian và dự án.

Trước giờ nhờ AI sửa bài cho mình. Giờ tới lượt sửa bài cho AI rồi nhận tiền thôi 😁

---

Wwow, If this is true, wow! Let's go Google!

Chưa ra mắt đã vượt mặt Claude và GPT, Gemini 4 Neon 2 khiến cộng đồng AI xôn xao vì bảng benchmark lan truyền trên mạng! 👀

Theo bảng điểm dự phóng:
→ Artificial Analysis Index: 67 điểm.
→ CursorBench 4.1: 72,4%.
→ Terminal-Bench 4.1: 74,6%.

Nhưng plot twist nằm ở dòng chữ nhỏ cuối ảnh: Toàn bộ điểm số của Neon 2 chỉ là dự phóng, không phải kết quả kiểm thử thực tế. Google cũng chưa chính thức công bố mô hình này.

AI chưa ra mắt, cộng đồng đã chấm điểm, xếp hạng rồi cho đi đấu với đối thủ. 😂

Nếu Google thực sự tung Neon 2 vào đầu năm 2027, anh em kỳ vọng nó cải thiện khả năng coding, tốc độ xử lý hay giảm giá token?

---

Antigravity cứ thế thôi 😔
"""

/// Bài mẫu kiểu giới thiệu repo/công cụ (giọng điềm tĩnh, liệt kê bằng "~")
let samplePostsTool = """
Ảnh chụp giấy tờ bị nghiêng, méo vẫn chuyển được thành văn bản cho AI đọc, bằng một repo hơn 86.000 sao trên GitHub.

MinerU của nhóm OpenDataLab chuyển PDF, ảnh scan và file Office sang văn bản gọn gàng, dành cho ai hay đưa tài liệu nhiều bảng, nhiều công thức cho AI và chịu gõ vài dòng lệnh để cài.

~ Đọc PDF, ảnh scan, Word, Excel, PowerPoint
~ Lấy được cả bảng, công thức và hình vẽ
~ Ghép lại bảng bị cắt qua hai trang
~ Mặc định xử lý trên máy, không tự gửi tài liệu đi
~ Tìm chữ trong những file đã đọc

Cài trên máy thì miễn phí, chạy được trên Windows, Mac, Linux, cần Python 3.11 đến 3.14; mức đọc cơ bản cần 2 GB RAM, mức chất lượng cao cần từ 8 GB. Giấy phép riêng dựa trên Apache 2.0, công ty rất lớn phải xin phép thêm. README chưa nhắc tới tiếng Việt.
"""
